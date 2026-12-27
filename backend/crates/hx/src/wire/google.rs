//! Google's Gemini.

use super::*;

pub(super) fn body(request: &Request) -> Value {
    let tag = request.to.tag();
    let picture = |mime: &str, data: &str| json!({ "inlineData": { "mimeType": mime, "data": data } });
    // From the third on they want proof that a call was theirs. This is how to say that there is none.
    let signs = !["gemini-1", "gemini-2"].iter().any(|old| request.to.model.id.contains(old));
    let mut contents: Vec<Value> = vec![];
    for message in request.history {
        let (own, mut parts, mut first) = (message.by == tag, vec![], true);
        for part in &message.parts {
            match part {
                Part::Text { text } if text.is_empty() => {}
                Part::Text { text } => parts.push(json!({ "text": text })),
                Part::Picture { mime, data } => parts.push(picture(mime, data)),
                Part::Call { name, args, extra, .. } => {
                    let mut call = json!({ "functionCall": { "name": name, "args": sound(args) } });
                    if own && extra.is_string() {
                        call["thoughtSignature"] = extra.clone();
                    } else if first && signs {
                        call["thoughtSignature"] = "skip_thought_signature_validator".into();
                    }
                    first = false;
                    parts.push(call);
                }
                Part::Result { name, text, pictures, failed, .. } => {
                    parts.push(json!({ "functionResponse": { "name": name, "response": { if *failed { "error" } else { "output" }: text } } }));
                    parts.extend(pictures.iter().map(|(mime, data)| picture(mime, data)));
                }
                Part::Thought { raw } if own => parts.push(raw.clone()),
                Part::Thought { .. } => {}
            }
        }
        if !parts.is_empty() {
            contents.push(json!({ "role": if message.role == Role::User { "user" } else { "model" }, "parts": parts }));
        }
    }
    let mut body = json!({ "systemInstruction": { "parts": [{ "text": request.system }] }, "contents": contents });
    if !request.tools.is_empty() {
        let all: Vec<Value> = request.tools.iter().map(|tool| json!({ "name": tool.name, "description": tool.about, "parametersJsonSchema": tool.schema })).collect();
        body["tools"] = json!([{ "functionDeclarations": all }]);
    }
    if let Some(effort) = request.effort.filter(|_| !request.plain) {
        body["generationConfig"] = json!({ "thinkingConfig": { "thinkingLevel": if matches!(effort, "xhigh" | "max") { "high" } else { effort } } });
    }
    body
}

#[derive(Default)]
pub(super) struct Ear {
    reply: Reply,
    done: bool,
}

impl Listen for Ear {
    fn hear(&mut self, event: &Value, tell: &mut (dyn FnMut(News) + Send)) -> Result<(), Fault> {
        if !event["error"].is_null() {
            let status = event["error"]["code"].as_u64().and_then(|code| u16::try_from(code).ok()).unwrap_or(500);
            return Err(fault("Google", status, &said_in(event), None));
        }
        let usage = &event["usageMetadata"];
        if usage.is_object() {
            let read = |key: &str| usage[key].as_u64().unwrap_or(0);
            let cached = read("cachedContentTokenCount");
            self.reply.usage = Usage { input: read("promptTokenCount").saturating_sub(cached), cached, output: read("candidatesTokenCount") + read("thoughtsTokenCount") };
        }
        if event["promptFeedback"]["blockReason"].is_string() {
            (self.done, self.reply.stop) = (true, Stop::Refused);
        }
        let candidate = &event["candidates"][0];
        for part in candidate["content"]["parts"].as_array().into_iter().flatten() {
            let sign = &part["thoughtSignature"];
            if part["functionCall"].is_object() {
                let call = &part["functionCall"];
                let id = call["id"].as_str().map_or_else(|| format!("call_{}", crate::store::key(6)), Into::into);
                self.reply.parts.push(Part::Call { id, name: call["name"].as_str().unwrap_or_default().into(), args: if call["args"].is_null() { json!({}) } else { call["args"].clone() }, extra: sign.clone() });
                tell(News::Call(&self.reply.parts[self.reply.parts.len() - 1]));
            } else if part["thought"] != true && let Some(text) = part["text"].as_str() {
                if !text.is_empty() {
                    tell(News::Text(text));
                    match self.reply.parts.last_mut() {
                        Some(Part::Text { text: before }) => before.push_str(text),
                        _ => self.reply.parts.push(Part::Text { text: text.into() }),
                    }
                }
                if !sign.is_null() {
                    self.reply.parts.push(Part::Thought { raw: json!({ "text": "", "thoughtSignature": sign }) });
                }
            }
        }
        match candidate["finishReason"].as_str() {
            None => {}
            Some("MALFORMED_FUNCTION_CALL" | "UNEXPECTED_TOOL_CALL") => return Err(Fault::passing("It wrote a call that cannot be read")),
            Some(why) => {
                self.done = true;
                self.reply.stop = match why { "MAX_TOKENS" => Stop::Length, "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" => Stop::Refused, _ => self.reply.stop };
            }
        }
        Ok(())
    }

    fn end(self: Box<Self>, _: &mut (dyn FnMut(News) + Send)) -> Option<Reply> {
        self.done.then_some(self.reply)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};

    #[test]
    fn a_talk_goes_there_and_back() {
        let history = talk(json!({ "text": "", "thoughtSignature": "t" }), "s".into());
        let to = chosen(Format::Google, "m");
        let sent = body(&asked(&to, &history, &[]));
        assert_eq!(sent["contents"][1]["parts"][2]["thoughtSignature"], "s");
        assert_eq!(sent["contents"][2]["parts"][0]["functionResponse"]["response"]["output"], "one");
        // Another model gets no proof that is not its own.
        let sent = body(&asked(&chosen(Format::Google, "gemini-3-pro"), &history, &[]));
        assert_eq!(sent["contents"][1]["parts"][1]["thoughtSignature"], "skip_thought_signature_validator");

        let (reply, told) = play(Box::<Ear>::default(), &[
            json!({ "candidates": [{ "content": { "parts": [{ "text": "hm", "thought": true }, { "text": "H" }] } }] }),
            json!({ "candidates": [{ "content": { "parts": [{ "text": "i" }, { "functionCall": { "name": "read", "args": {} }, "thoughtSignature": "s" }] }, "finishReason": "STOP" }], "usageMetadata": { "promptTokenCount": 8, "candidatesTokenCount": 2, "thoughtsTokenCount": 3 } }),
        ]);
        let reply = reply.unwrap();
        assert_eq!(told, ["H", "i", "read{}"]);
        assert_eq!(reply.parts[0], Part::Text { text: "Hi".into() });
        assert_eq!(reply.usage.output, 5);
    }
}
