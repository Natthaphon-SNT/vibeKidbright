use serde_json::{json, Value};
use std::collections::HashMap;

pub(super) fn uses_responses(base_url: &str, model: &str) -> bool {
    reqwest::Url::parse(base_url).is_ok_and(|url| {
        url.scheme() == "https" && url.host_str() == Some("api.openai.com")
    }) && model.starts_with("gpt-6")
}

pub(super) fn request(
    model: &str,
    messages: &[Value],
    tools: &[Value],
    previous_outputs: &HashMap<String, Vec<Value>>,
) -> Value {
    let mut input = Vec::new();
    let mut instructions = "";
    for message in messages {
        match message["role"].as_str() {
            Some("system") => instructions = message["content"].as_str().unwrap_or(""),
            Some("tool") => input.push(json!({
                "type": "function_call_output", "call_id": message["tool_call_id"],
                "output": message["content"]
            })),
            Some(role) => {
                let calls = message["tool_calls"].as_array().map_or(&[][..], Vec::as_slice);
                if let Some(output) = calls.first().and_then(|call| call["id"].as_str())
                    .and_then(|id| previous_outputs.get(id))
                {
                    input.extend(output.iter().cloned());
                    continue;
                }
                let content = &message["content"];
                if let Some(parts) = content.as_array() {
                    let parts: Vec<_> = parts.iter().filter_map(|part| {
                        match part["type"].as_str()? {
                            "text" => Some(json!({"type": "input_text", "text": part["text"]})),
                            "image_url" => Some(json!({"type": "input_image",
                                "image_url": part["image_url"]["url"], "detail": "auto"})),
                            _ => None,
                        }
                    }).collect();
                    if !parts.is_empty() {
                        input.push(json!({"role": role, "content": parts}));
                    }
                } else if let Some(text) = content.as_str().filter(|text| !text.is_empty()) {
                    input.push(json!({"role": role, "content": text}));
                }
                for call in calls {
                    input.push(json!({
                        "type": "function_call", "call_id": call["id"],
                        "name": call["function"]["name"], "arguments": call["function"]["arguments"]
                    }));
                }
            }
            None => {}
        }
    }
    let tools: Vec<_> = tools.iter().map(|tool| json!({
        "type": "function", "name": tool["function"]["name"],
        "description": tool["function"]["description"],
        "parameters": tool["function"]["parameters"], "strict": false
    })).collect();
    json!({
        "model": model, "instructions": instructions, "input": input, "tools": tools,
        "stream": true, "store": false, "include": ["reasoning.encrypted_content"],
        "reasoning": {"effort": "medium"}
    })
}

pub(super) fn completed_output(event: &Value) -> Result<&[Value], String> {
    let response = &event["response"];
    if response["status"].as_str() != Some("completed") {
        return Err("OpenAI response ended before completion.".into());
    }
    response["output"].as_array().map(Vec::as_slice)
        .ok_or_else(|| "OpenAI response did not contain output.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_the_responses_items_and_tool_output_in_order_without_storing() {
        let messages = [
            json!({"role":"system","content":"instructions"}),
            json!({"role":"user","content":[{"type":"text","text":"test"},
                {"type":"image_url","image_url":{"url":"data:image/png;base64,test"}}]}),
            json!({"role":"assistant","content":"","tool_calls":[{"id":"call_1",
                "function":{"name":"read","arguments":"{}"}}]}),
            json!({"role":"tool","tool_call_id":"call_1","content":"result"}),
        ];
        let output = vec![
            json!({"type":"reasoning","id":"rs_1","summary":[],"encrypted_content":"opaque"}),
            json!({"type":"function_call","id":"fc_1","call_id":"call_1","name":"read","arguments":"{}"}),
        ];
        let body = request("gpt-6.2-sol", &messages,
            &[json!({"type":"function","function":{"name":"read","description":"Read",
                "parameters":{"type":"object"}}})],
            &HashMap::from([("call_1".into(), output.clone())]));
        assert_eq!(body["instructions"], "instructions");
        assert_eq!(body["input"][0]["content"][1]["type"], "input_image");
        assert_eq!(body["input"][1], output[0]);
        assert_eq!(body["input"][2], output[1]);
        assert_eq!(body["input"][3], json!({"type":"function_call_output","call_id":"call_1","output":"result"}));
        assert_eq!(body["tools"][0]["name"], "read");
        assert_eq!(body["store"], false);
        assert!(completed_output(&json!({"response":{"status":"incomplete","output":output}})).is_err());
        assert!(uses_responses("https://api.openai.com/v1", "gpt-6.2-sol"));
        assert!(!uses_responses("https://openrouter.ai/api/v1", "gpt-6.2-sol"));
    }
}
