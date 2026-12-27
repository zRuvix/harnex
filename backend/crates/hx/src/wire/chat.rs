//! OpenAI's Chat Completions, which nearly everybody speaks, each a little differently.

use super::*;

pub(super) fn body(request: &Request) -> Value {
    let tag = request.to.tag();
    let mut messages = vec![json!({ "role": "system", "content": request.system })];
    for message in request.history {
        if message.role == Role::Assistant {
            messages.extend(assistant(message, message.by == tag));
            continue;
        }
        let mut content = vec![];
        for part in &message.parts {
            match part {
                Part::Text { text } => content.push(json!({ "type": "text", "text": text })),
                Part::Picture { mime, data } => content.push(picture(mime, data)),
                Part::Result { id, text, pictures, .. } => {
                    messages.push(json!({ "role": "tool", "tool_call_id": id, "content": if text.is_empty() { "(nothing)" } else { text } }));
                    // There is no room for them in the result itself.
                    content.extend(pictures.iter().map(|(mime, data)| picture(mime, data)));
                }
                Part::Call { .. } | Part::Thought { .. } => {}
            }
        }
        if content.iter().all(|each| each["type"] == "text") && !content.is_empty() {
            // Small servers only know plain text.
            let text = content.iter().filter_map(|each| each["text"].as_str()).collect::<Vec<_>>().join("\n\n");
            messages.push(json!({ "role": "user", "content": text }));
        } else if !content.is_empty() {
            messages.push(json!({ "role": "user", "content": content }));
        }
    }
    let mut body = json!({ "model": request.to.model.id, "messages": messages, "stream": true });
    if !request.tools.is_empty() {
        body["tools"] = request.tools.iter().map(|tool| json!({ "type": "function", "function": { "name": tool.name, "description": tool.about, "parameters": tool.schema } })).collect();
    }
    if !request.plain {
        body["stream_options"] = json!({ "include_usage": true });
        if let Some(effort) = request.effort {
            body["reasoning_effort"] = if effort == "max" { "xhigh" } else { effort }.into();
        }
        if is_at(&request.to.endpoint, "openai.com") {
            body["prompt_cache_key"] = request.session.into();
        }
    }
    body
}

fn picture(mime: &str, data: &str) -> Value {
    json!({ "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{data}") } })
}

fn assistant(message: &Message, own: bool) -> Option<Value> {
    let text: String = message.parts.iter().filter_map(|part| if let Part::Text { text } = part { Some(text.as_str()) } else { None }).collect();
    let calls: Vec<Value> = message.parts.iter().filter_map(|part| {
        let Part::Call { id, name, args, extra } = part else { return None };
        let mut call = json!({ "id": id, "type": "function", "function": { "name": name, "arguments": sound(args).to_string() } });
        if own && !extra.is_null() {
            call["extra_content"] = extra.clone();
        }
        Some(call)
    }).collect();
    if text.is_empty() && calls.is_empty() {
        return None;
    }
    let mut all = json!({ "role": "assistant", "content": if text.is_empty() { Value::Null } else { text.into() } });
    if !calls.is_empty() {
        all["tool_calls"] = calls.into();
        // Those that think between two tools want to be reminded of what they thought.
        for part in message.parts.iter().filter(|_| own) {
            if let Part::Thought { raw } = part {
                for (key, value) in raw.as_object().into_iter().flatten() {
                    all[key] = value.clone();
                }
            }
        }
    }
    Some(all)
}

#[derive(Default)]
struct Open {
    at: u64,
    id: String,
    name: String,
    args: String,
    extra: Value,
}

#[derive(Default)]
pub(super) struct Ear {
    text: String,
    thought: String,
    details: Vec<Value>,
    open: Option<Open>,
    calls: Vec<Part>,
    usage: Usage,
    stop: Stop,
    done: bool,
}

impl Ear {
    fn close(&mut self, tell: &mut (dyn FnMut(News) + Send)) {
        let Some(open) = self.open.take() else { return };
        // Not everybody gives them a name. Without one a result could not be told from another.
        let id = if open.id.is_empty() { format!("call_{}", crate::store::key(6)) } else { open.id };
        self.calls.push(Part::Call { id, name: open.name, args: input(&open.args), extra: open.extra });
        tell(News::Call(&self.calls[self.calls.len() - 1]));
    }
}

impl Listen for Ear {
    fn hear(&mut self, event: &Value, tell: &mut (dyn FnMut(News) + Send)) -> Result<(), Fault> {
        if !event["error"].is_null() {
            let status = event["error"]["code"].as_u64().and_then(|code| u16::try_from(code).ok()).unwrap_or(500);
            return Err(fault("The endpoint", status, &said_in(event), None));
        }
        let usage = &event["usage"];
        if usage.is_object() {
            let read = |path: &str| usage.pointer(path).and_then(Value::as_u64).unwrap_or(0);
            let cached = read("/prompt_tokens_details/cached_tokens").max(read("/prompt_cache_hit_tokens"));
            self.usage = Usage { input: read("/prompt_tokens").saturating_sub(cached), cached, output: read("/completion_tokens") };
        }
        let choice = &event["choices"][0];
        let delta = &choice["delta"];
        if let Some(text) = delta["content"].as_str().filter(|text| !text.is_empty()) {
            self.text.push_str(text);
            tell(News::Text(text));
        }
        if let Some(text) = delta["reasoning_content"].as_str() {
            self.thought.push_str(text);
        }
        self.details.extend(delta["reasoning_details"].as_array().into_iter().flatten().cloned());
        for call in delta["tool_calls"].as_array().into_iter().flatten() {
            let id = call["id"].as_str().unwrap_or_default();
            let new = self.open.as_ref().is_none_or(|open| call["index"].as_u64().is_some_and(|at| at != open.at) || (!id.is_empty() && !open.id.is_empty() && id != open.id));
            if new {
                self.close(tell);
                self.open = Some(Open { at: call["index"].as_u64().unwrap_or(0), id: id.into(), ..Open::default() });
            }
            let Some(open) = &mut self.open else { continue };
            open.name.push_str(call["function"]["name"].as_str().unwrap_or_default());
            match &call["function"]["arguments"] {
                Value::String(more) => open.args.push_str(more),
                all @ Value::Object(_) => open.args = all.to_string(),
                _ => {}
            }
            if !call["extra_content"].is_null() {
                open.extra = call["extra_content"].clone();
            }
        }
        if let Some(why) = choice["finish_reason"].as_str() {
            self.close(tell);
            self.done = true;
            match why {
                "length" => self.stop = Stop::Length,
                "content_filter" => self.stop = Stop::Refused,
                _ => {}
            }
        }
        Ok(())
    }

    fn end(mut self: Box<Self>, tell: &mut (dyn FnMut(News) + Send)) -> Option<Reply> {
        if !self.done {
            return None;
        }
        self.close(tell);
        let mut raw = serde_json::Map::new();
        if !self.thought.is_empty() {
            raw.insert("reasoning_content".into(), self.thought.into());
        }
        if !self.details.is_empty() {
            raw.insert("reasoning_details".into(), self.details.into());
        }
        let mut parts = vec![];
        if !raw.is_empty() {
            parts.push(Part::Thought { raw: raw.into() });
        }
        if !self.text.is_empty() {
            parts.push(Part::Text { text: self.text });
        }
        parts.extend(self.calls);
        Some(Reply { parts, stop: self.stop, usage: self.usage })
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};

    #[test]
    fn a_talk_is_written_down() {
        let history = talk(json!({ "reasoning_content": "hm" }), json!({ "google": 1 }));
        let to = chosen(Format::Chat, "m");
        let sent = body(&asked(&to, &history, &[]));
        let all = sent["messages"].as_array().unwrap();
        assert_eq!(all.iter().map(|each| each["role"].as_str().unwrap()).collect::<Vec<_>>(), ["system", "user", "assistant", "tool", "user"]);
        assert_eq!((&all[2]["reasoning_content"], &all[2]["tool_calls"][0]["extra_content"]["google"]), (&json!("hm"), &json!(1)));
        assert_eq!(all[2]["tool_calls"][0]["function"]["arguments"], "{\"path\":\"a\"}");
        assert_eq!(all[1]["content"], "look");
        assert_eq!(all[4]["content"][0]["type"], "image_url");
    }

    #[test]
    fn two_calls_side_by_side() {
        let call = |call: Value| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] });
        let (reply, told) = play(Box::<Ear>::default(), &[
            json!({ "choices": [{ "delta": { "content": "Hi", "reasoning_content": "hm" } }] }),
            call(json!({ "index": 0, "id": "a", "function": { "name": "read", "arguments": "" } })),
            call(json!({ "index": 0, "function": { "arguments": "{\"p\":1}" } })),
            call(json!({ "index": 1, "id": "b", "function": { "name": "grep", "arguments": "{bad" } })),
            json!({ "choices": [{ "delta": {}, "finish_reason": "tool_calls" }] }),
            json!({ "choices": [], "usage": { "prompt_tokens": 100, "completion_tokens": 5, "prompt_tokens_details": { "cached_tokens": 60 } } }),
        ]);
        let reply = reply.unwrap();
        assert_eq!(told, ["Hi", "read{\"p\":1}", "grep\"{bad\""]);
        assert_eq!(reply.usage, Usage { input: 40, cached: 60, output: 5 });
        assert_eq!(reply.parts.len(), 4);
    }
}
