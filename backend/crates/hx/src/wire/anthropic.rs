//! Anthropic's Messages.

use super::*;

/// The older ones have no way to think that fits here.
fn thinks(model: &str) -> bool {
    let model = model.to_lowercase();
    model.contains("claude") && !["claude-3", "4-5", "4.5", "4-1", "4.1", "4-0", "4-2025", "claude-2", "claude-instant"].iter().any(|old| model.contains(old)) && !model.ends_with("-4")
}

pub(super) fn body(request: &Request) -> Value {
    let mark = json!({ "type": "ephemeral" });
    let model = &request.to.model;
    let tag = request.to.tag();
    let mut messages: Vec<Value> = vec![];
    for message in request.history {
        let content: Vec<Value> = message.parts.iter().filter_map(|part| write(part, message.by == tag && !request.plain)).collect();
        if !content.is_empty() {
            messages.push(json!({ "role": if message.role == Role::User { "user" } else { "assistant" }, "content": content }));
        }
    }
    // Everything up to here is stored there, and so was everything up to the question before.
    for message in messages.iter_mut().rev().filter(|message| message["role"] == "user").take(2) {
        if let Some(last) = message["content"].as_array_mut().and_then(|content| content.last_mut()) {
            last["cache_control"] = mark.clone();
        }
    }
    let itself = is_at(&request.to.endpoint, "anthropic.com");
    let tools: Vec<Value> = request.tools.iter().map(|tool| {
        let mut each = json!({ "name": tool.name, "description": tool.about, "input_schema": tool.schema });
        if itself {
            each["eager_input_streaming"] = true.into();
        }
        each
    }).collect();
    let mut body = json!({
        "model": model.id,
        "max_tokens": if model.output > 0 { model.output.min(128_000) } else { 32_000 },
        "stream": true,
        "system": [{ "type": "text", "text": request.system, "cache_control": mark }],
        "messages": messages,
    });
    if !tools.is_empty() {
        body["tools"] = tools.into();
    }
    if !request.plain && thinks(&model.id) {
        body["thinking"] = json!({ "type": "adaptive" });
        if let Some(effort) = request.effort {
            body["output_config"] = json!({ "effort": effort });
        }
    }
    body
}

fn write(part: &Part, own: bool) -> Option<Value> {
    let picture = |mime: &str, data: &str| json!({ "type": "image", "source": { "type": "base64", "media_type": mime, "data": data } });
    Some(match part {
        Part::Text { text } if text.trim().is_empty() => return None,
        Part::Text { text } => json!({ "type": "text", "text": text }),
        Part::Picture { mime, data } => picture(mime, data),
        Part::Call { id, name, args, .. } => json!({ "type": "tool_use", "id": id, "name": name, "input": sound(args) }),
        Part::Result { id, text, pictures, failed, .. } => {
            let mut content = vec![json!({ "type": "text", "text": if text.is_empty() { "(nothing)" } else { text } })];
            content.extend(pictures.iter().map(|(mime, data)| picture(mime, data)));
            json!({ "type": "tool_result", "tool_use_id": id, "content": content, "is_error": failed })
        }
        Part::Thought { raw } if own => raw.clone(),
        Part::Thought { .. } => return None,
    })
}

#[derive(Default)]
pub(super) struct Ear {
    reply: Reply,
    block: Value,
    text: String,
    done: bool,
}

impl Listen for Ear {
    fn hear(&mut self, event: &Value, tell: &mut (dyn FnMut(News) + Send)) -> Result<(), Fault> {
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => self.count(&event["message"]["usage"]),
            "content_block_start" => {
                self.block = event["content_block"].clone();
                self.text = self.block["text"].as_str().unwrap_or_default().into();
            }
            "content_block_delta" => {
                let delta = &event["delta"];
                match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => {
                        let text = delta["text"].as_str().unwrap_or_default();
                        self.text.push_str(text);
                        tell(News::Text(text));
                    }
                    "input_json_delta" => self.text.push_str(delta["partial_json"].as_str().unwrap_or_default()),
                    "thinking_delta" => self.append("thinking", &delta["thinking"]),
                    "signature_delta" => self.append("signature", &delta["signature"]),
                    _ => {}
                }
            }
            "content_block_stop" => {
                let (block, text) = (self.block.take(), std::mem::take(&mut self.text));
                match block["type"].as_str().unwrap_or_default() {
                    "text" => self.reply.parts.push(Part::Text { text }),
                    "tool_use" => {
                        // Some give the input at once and not piece by piece.
                        let args = if text.is_empty() { sound(&block["input"]) } else { input(&text) };
                        let args = if text.is_empty() && block["input"].is_null() { json!({}) } else { args };
                        self.reply.parts.push(Part::Call { id: block["id"].as_str().unwrap_or_default().into(), name: block["name"].as_str().unwrap_or_default().into(), args, extra: Value::Null });
                        tell(News::Call(&self.reply.parts[self.reply.parts.len() - 1]));
                    }
                    "" => {}
                    _ => self.reply.parts.push(Part::Thought { raw: block }),
                }
            }
            "message_delta" => {
                self.count(&event["usage"]);
                match event["delta"]["stop_reason"].as_str() {
                    Some("max_tokens" | "model_context_window_exceeded") => self.reply.stop = Stop::Length,
                    Some("refusal") => self.reply.stop = Stop::Refused,
                    _ => {}
                }
            }
            "message_stop" => self.done = true,
            "error" => {
                let error = &event["error"];
                let status = match error["type"].as_str() { Some("invalid_request_error") => 400, Some("authentication_error") => 401, _ => 529 };
                return Err(fault("The endpoint", status, error["message"].as_str().unwrap_or_default(), None));
            }
            _ => {}
        }
        Ok(())
    }

    fn end(self: Box<Self>, _: &mut (dyn FnMut(News) + Send)) -> Option<Reply> {
        self.done.then_some(self.reply)
    }
}

impl Ear {
    fn append(&mut self, key: &str, more: &Value) {
        let all = format!("{}{}", self.block[key].as_str().unwrap_or_default(), more.as_str().unwrap_or_default());
        self.block[key] = all.into();
    }

    /// The end repeats what was said at the start, in newer versions. The last one counts.
    fn count(&mut self, usage: &Value) {
        let read = |key: &str| usage[key].as_u64();
        if read("input_tokens").is_some() || read("cache_creation_input_tokens").is_some() {
            self.reply.usage.input = read("input_tokens").unwrap_or(0) + read("cache_creation_input_tokens").unwrap_or(0);
        }
        if let Some(cached) = read("cache_read_input_tokens") {
            self.reply.usage.cached = cached;
        }
        if let Some(output) = read("output_tokens") {
            self.reply.usage.output = output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};

    #[test]
    fn thoughts_go_back_as_they_came_and_only_to_the_same_model() {
        let raw = json!({ "type": "thinking", "thinking": "", "signature": "s" });
        let history = talk(raw.clone(), Value::Null);
        let to = chosen(Format::Anthropic, "m");
        let sent = body(&asked(&to, &history, &[]));
        assert_eq!(sent["messages"][1]["content"][0], raw);
        assert_eq!(sent["messages"][2]["content"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(sent["messages"][2]["content"][0]["content"][1]["source"]["media_type"], "image/png");
        assert!(sent.get("thinking").is_none(), "Only those that are known to think are told to");
        let other = chosen(Format::Anthropic, "claude-opus-5-6");
        let sent = body(&asked(&other, &history, &[]));
        assert_eq!(sent["messages"][1]["content"][0]["type"], "text");
        assert_eq!((&sent["thinking"]["type"], &sent["output_config"]["effort"]), (&json!("adaptive"), &json!("high")));
        assert!(!thinks("claude-haiku-4-5") && !thinks("claude-sonnet-4-20250514") && thinks("claude-opus-4-6"));
    }

    #[test]
    fn a_reply_is_put_together() {
        let (reply, told) = play(Box::<Ear>::default(), &[
            json!({ "type": "message_start", "message": { "usage": { "input_tokens": 3, "cache_read_input_tokens": 90, "cache_creation_input_tokens": 7, "output_tokens": 1 } } }),
            json!({ "type": "content_block_start", "content_block": { "type": "thinking", "thinking": "", "signature": "" } }),
            json!({ "type": "content_block_delta", "delta": { "type": "signature_delta", "signature": "ab" } }),
            json!({ "type": "content_block_stop" }),
            json!({ "type": "content_block_start", "content_block": { "type": "text", "text": "" } }),
            json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": "Hi" } }),
            json!({ "type": "content_block_stop" }),
            json!({ "type": "content_block_start", "content_block": { "type": "tool_use", "id": "t", "name": "read", "input": {} } }),
            json!({ "type": "content_block_delta", "delta": { "type": "input_json_delta", "partial_json": "{\"path\":" } }),
            json!({ "type": "content_block_delta", "delta": { "type": "input_json_delta", "partial_json": "\"a\"}" } }),
            json!({ "type": "content_block_stop" }),
            json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use" }, "usage": { "output_tokens": 20 } }),
            json!({ "type": "message_stop" }),
        ]);
        let reply = reply.unwrap();
        assert_eq!(told, ["Hi", "read{\"path\":\"a\"}"]);
        assert_eq!(reply.usage, Usage { input: 10, cached: 90, output: 20 });
        assert_eq!(reply.parts[0], Part::Thought { raw: json!({ "type": "thinking", "thinking": "", "signature": "ab" }) });
        // One that breaks off is no reply.
        assert!(play(Box::<Ear>::default(), &[json!({ "type": "message_start", "message": {} })]).0.is_none());
    }
}
