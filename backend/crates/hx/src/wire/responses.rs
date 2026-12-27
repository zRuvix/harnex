//! OpenAI's Responses. Nothing is stored there: the whole talk goes along each time.

use super::*;

pub(super) fn body(request: &Request) -> Value {
    let tag = request.to.tag();
    let mut all: Vec<Value> = vec![];
    let picture = |mime: &str, data: &str| json!({ "type": "input_image", "image_url": format!("data:{mime};base64,{data}") });
    for message in request.history {
        let mut content = vec![];
        for part in &message.parts {
            match part {
                Part::Text { text } if message.role == Role::User => content.push(json!({ "type": "input_text", "text": text })),
                Part::Text { text } if text.is_empty() => {}
                Part::Text { text } => all.push(json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": text }] })),
                Part::Picture { mime, data } => content.push(picture(mime, data)),
                Part::Call { id, name, args, .. } => all.push(json!({ "type": "function_call", "call_id": id, "name": name, "arguments": sound(args).to_string() })),
                Part::Result { id, text, pictures, .. } => {
                    let text = if text.is_empty() { "(nothing)" } else { text };
                    let output = if pictures.is_empty() { json!(text) } else { std::iter::once(json!({ "type": "input_text", "text": text })).chain(pictures.iter().map(|(mime, data)| picture(mime, data))).collect() };
                    all.push(json!({ "type": "function_call_output", "call_id": id, "output": output }));
                }
                Part::Thought { raw } if message.by == tag && !request.plain => all.push(raw.clone()),
                Part::Thought { .. } => {}
            }
        }
        if !content.is_empty() {
            all.push(json!({ "type": "message", "role": "user", "content": content }));
        }
    }
    let mut body = json!({ "model": request.to.model.id, "instructions": request.system, "input": all, "stream": true, "store": false });
    if !request.tools.is_empty() {
        body["tools"] = request.tools.iter().map(|tool| json!({ "type": "function", "name": tool.name, "description": tool.about, "parameters": tool.schema, "strict": false })).collect();
    }
    if !request.plain {
        body["include"] = json!(["reasoning.encrypted_content"]);
        body["prompt_cache_key"] = request.session.into();
        body["parallel_tool_calls"] = true.into();
        if let Some(effort) = request.effort {
            body["reasoning"] = json!({ "effort": if effort == "max" { "xhigh" } else { effort } });
        }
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
        match event["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" => tell(News::Text(event["delta"].as_str().unwrap_or_default())),
            "response.output_item.done" => {
                let item = &event["item"];
                match item["type"].as_str().unwrap_or_default() {
                    "message" => {
                        let text: String = item["content"].as_array().into_iter().flatten().filter_map(|each| each["text"].as_str().or(each["refusal"].as_str())).collect();
                        self.reply.parts.push(Part::Text { text });
                    }
                    "function_call" => {
                        self.reply.parts.push(Part::Call { id: item["call_id"].as_str().unwrap_or_default().into(), name: item["name"].as_str().unwrap_or_default().into(), args: input(item["arguments"].as_str().unwrap_or_default()), extra: Value::Null });
                        tell(News::Call(&self.reply.parts[self.reply.parts.len() - 1]));
                    }
                    "reasoning" if item["encrypted_content"].is_string() => {
                        let mut raw = item.clone();
                        // It is not stored there, so nobody could find it by its name.
                        raw.as_object_mut().map(|raw| (raw.remove("id"), raw.remove("status")));
                        self.reply.parts.push(Part::Thought { raw });
                    }
                    _ => {}
                }
            }
            what @ ("response.completed" | "response.incomplete") => {
                self.done = true;
                let response = &event["response"];
                let read = |path: &str| response["usage"].pointer(path).and_then(Value::as_u64).unwrap_or(0);
                let cached = read("/input_tokens_details/cached_tokens");
                self.reply.usage = Usage { input: read("/input_tokens").saturating_sub(cached), cached, output: read("/output_tokens") };
                if what.ends_with("incomplete") {
                    self.reply.stop = if response["incomplete_details"]["reason"] == "content_filter" { Stop::Refused } else { Stop::Length };
                }
            }
            "response.failed" | "error" => {
                let error = if event["response"]["error"].is_object() { &event["response"]["error"] } else if event["error"].is_object() { &event["error"] } else { event };
                let status = match error["code"].as_str().unwrap_or_default() { "context_length_exceeded" | "invalid_prompt" => 400, "insufficient_quota" => 402, _ => 500 };
                return Err(fault("The endpoint", status, &format!("{} {}", error["message"].as_str().unwrap_or_default(), error["code"].as_str().unwrap_or_default()), None));
            }
            _ => {}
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
        let thought = json!({ "type": "reasoning", "encrypted_content": "x", "summary": [] });
        let history = talk(thought.clone(), Value::Null);
        let to = chosen(Format::Responses, "m");
        let sent = body(&asked(&to, &history, &[]));
        let kinds: Vec<_> = sent["input"].as_array().unwrap().iter().map(|each| each["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["message", "reasoning", "message", "function_call", "function_call_output"]);
        assert_eq!((&sent["store"], &sent["reasoning"]["effort"]), (&json!(false), &json!("high")));

        let (reply, told) = play(Box::<Ear>::default(), &[
            json!({ "type": "response.output_item.done", "item": { "type": "reasoning", "id": "r", "encrypted_content": "x", "summary": [] } }),
            json!({ "type": "response.output_text.delta", "delta": "Hi" }),
            json!({ "type": "response.output_item.done", "item": { "type": "message", "content": [{ "type": "output_text", "text": "Hi" }] } }),
            json!({ "type": "response.output_item.done", "item": { "type": "function_call", "call_id": "c", "name": "read", "arguments": "{}" } }),
            json!({ "type": "response.completed", "response": { "usage": { "input_tokens": 9, "output_tokens": 2, "input_tokens_details": { "cached_tokens": 4 } } } }),
        ]);
        let reply = reply.unwrap();
        assert_eq!(told, ["Hi", "read{}"]);
        assert_eq!(reply.parts[0], Part::Thought { raw: thought });
        assert_eq!(reply.usage, Usage { input: 5, cached: 4, output: 2 });
    }
}
