#![allow(unused)]

use clap::{CommandFactory,Parser};
use chrono::Local;
use url::Url;
use std::path::PathBuf;
use std::fs::{self,File,OpenOptions};
use std::io::{Read,Write};
use std::env;
use serde::ser::StdError;
use base64::{engine::general_purpose, Engine};
use std::process::ExitCode;

pub mod helpers;
mod openaiapi;
mod tools;
use tools::Dispatcher;

#[cfg(test)]
mod test;

#[derive(Parser)]
struct Cli {
	chat_id: String,
	#[arg(num_args = 0..)]
	/// The message to send to the assistant.
	/// Prefix a filename with @ to send that file as your message.
	/// Only text and images (jpg, png) are supported.
	/// Use - to read from stdin (must appear at most once)
	/// stdin must be UTF-8, images are not supported (for stdin).
	messages: Option<Vec<String>>,
	#[clap(long, default_value = "user")]
	role: String,
	#[clap(long, default_value = "data")]
	config_dir: PathBuf,
	#[clap(long, default_value = "chats")]
	chats_dir: PathBuf,
	#[clap(long, default_value = "false")]
	write_req_resp: bool,
	#[clap(long)]
	/// overwrite system prompt with the content of this file
	system_prompt: Option<String>,
	#[clap(long)]
	/// use this file as the chat template (defaults to "config_dir/empty_chat.json")
	chat_template: Option<String>,
	#[clap(long)]
	/// dump the current chat in a nice format
	dump: bool,
	#[clap(long)]
	/// function name when role is tool
	name: Option<String>,
	#[clap(long)]
	/// tool call id (default is to use the id of the last tool call that does not have a response)
	tool_call_id: Option<String>,
	#[clap(long)]
	/// this is not currently used for anything
	pretend: bool,
	#[clap(long, default_value = "false")]
	/// just append the message, do not perform an API call
	no_network: bool,
}

fn make_content_part(message: &str) -> Result<openaiapi::ContentPart, Box<dyn std::error::Error>> {
	let res = if message.starts_with('@') {
		// filename
		let mut filename = message.to_string();
		filename.remove(0);
		let mut content = String::new();
		if filename.ends_with("png") {
			let bytes = std::fs::read(&filename)?;
			content.push_str("data:image/png;base64,");
			content.push_str(&general_purpose::STANDARD.encode(&bytes));
			openaiapi::ContentPart::ImageUrl { image_url: openaiapi::ImageUrlContent { url: content } }
		} else if filename.ends_with("jpg") {
			let bytes = std::fs::read(&filename)?;
			content.push_str("data:image/jpeg;base64,");
			content.push_str(&general_purpose::STANDARD.encode(&bytes));
			openaiapi::ContentPart::ImageUrl { image_url: openaiapi::ImageUrlContent { url: content } }
		} else {
			// assume the file is a text file
			File::open(&filename)?.read_to_string(&mut content)?;
			openaiapi::ContentPart::Text { text: content }
		}
	} else if message == "-" {
		// stdin
		openaiapi::ContentPart::Text { text: helpers::read_stdin()? }
	} else if message == "" {
		openaiapi::ContentPart::Text { text: "".to_string() }
	} else {
		// message supplied on command line
		openaiapi::ContentPart::Text { text: message.to_string() }
	};
	Ok(res)
}

async fn main_internal() -> Result<(), Box<dyn std::error::Error>> {
	let args = Cli::parse();

	let azure_api_key = env::var("AZURE_API_KEY");
	let azure_api_base = env::var("AZURE_API_BASE");
	let azure_api_version = env::var("AZURE_API_VERSION");

	let openaicompat_api_key = env::var("OAICOMPAT_API_KEY");
	let openaicompat_api_base = env::var("OAICOMPAT_API_BASE");
	let openaicompat_model_name = env::var("OAICOMPAT_MODEL_NAME");

	let current_dir = env::current_dir()?;
	let current_dir_str = current_dir.to_string_lossy();

	let (api_url, api_key) = if let (Ok(key), Ok(base), Ok(ver)) = (azure_api_key, azure_api_base, azure_api_version) {
		let url_base = format!("{}chat/completions?api-version={}", base, ver);
		(url_base, key)
	} else if let (Ok(key), Ok(base)) = (openaicompat_api_key, openaicompat_api_base) {
		let url_base = format!("{}/chat/completions", base);
		(url_base, key)
	} else {
		return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "Ooops! no environment variables")));
	};

	// If there are some messages
	// if this is true then messages.len() must be > 0 I think.
	if let Some(messages) = args.messages.as_ref() {
		let mut count = 0;
		for message in messages {
			if message == "-" {
				count = count + 1;
				if (count > 1) {
					return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "Cannot have more than one stdin/- argument!")));
				}
			}
		}
		if count > 0 {
			if let Some(message) = messages.last() {
				if (message != "-") {
					return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "Stdin must be the last positional argument")));
				}
			}
		}

		if messages.len() > 0 && args.role == "tool" && args.name.is_none() {
			let mut cmd = Cli::command();
			cmd.error(
				clap::error::ErrorKind::ArgumentConflict,
				"When adding a message as a function role a function name is required, see --help",
				).exit();
		}
	}

	let mut ctx = openaiapi::ChatContext::new(args.config_dir, args.chats_dir, api_url, api_key)?;
	if let (Ok(model_name)) = openaicompat_model_name {
		ctx.set_model_name(&model_name);
	}
	ctx.set_cwd(&current_dir_str);
	ctx.write_req_resp = args.write_req_resp;
	ctx.load_or_new_chat(&args.chat_id, &args.chat_template)?;

	if args.dump {
		for message in ctx.chat.as_ref().unwrap().messages.iter() {
			println!("{}", message.human_readable_string());
		}
		return Ok(());
	}

	if let Some(system_prompt) = args.system_prompt {
		let overrwrite_system_prompt = fs::read_to_string(&system_prompt)?;
		ctx.set_system_prompt(&overrwrite_system_prompt)?;
	}

	// Construct the parts of the content to be sent to the LLM
	// allows for mulitmodal queries
	let content = if let Some(messages) = args.messages.as_ref() {
		let mut content_parts: Vec<openaiapi::ContentPart> = Vec::new();
		for message in messages {
			let part = make_content_part(message)?;
			content_parts.push(part);
		}
		if content_parts.len() == 1 {
			if let openaiapi::ContentPart::Text { text } = &content_parts[0] {
				openaiapi::MessageContent::Simple(text.to_string())
			} else {
				openaiapi::MessageContent::Multi(content_parts)
			}
		} else {
			openaiapi::MessageContent::Multi(content_parts)
		}
	} else {
		openaiapi::MessageContent::None()
	};


	println!("Got chat_id: {} running role {}", &args.chat_id, args.role);

	// Roles: user, assistant, tool

	// ...
	// ...

	// See what kind of message the last message was
	let mut last_message = ctx.get_last_message()?;

	if args.role == "user" {
		// Attempt to add the message...
		//if let openaiapi::MessageContent::None() = &content {
		if matches!(content, openaiapi::MessageContent::None()) {
			println!("Got None()");
		} else {
			println!("Role is user and message(s) exist");
			//ctx.add_normal_message(&args.role, content.clone())?;
		}
	}

	//ctx.save_chat()?;
	//return Ok(());

	// if the last message was posted by assistant then lets see if there are pending tool calls
	if &last_message.role == "assistant" && matches!(content, openaiapi::MessageContent::None()) {
		println!("last message was posted by assistant");
		// are there any pending tool calls
		let mut pending_tool_calls = last_message.tool_calls.is_some();
		if pending_tool_calls {
			if let Some(tool_calls) = &last_message.tool_calls && tool_calls.len() == 0 {
				pending_tool_calls = false;
			}
		}
		if pending_tool_calls == false {
			println!("the last message was from the assistant and it does not want to call tools... your turn!");
			return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "There are no pending tool calls")));
		}
	}

	if args.role == "tool" && ctx.get_last_pending_tool_call_id()?.is_none() {
		eprintln!("there are no pending tool calls");
		return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "There are no pending tool calls")));
	}

	if let Some(tool_call_id) = ctx.get_last_pending_tool_call_id()? {
		println!("Tool call is pending...");
		let mut tool_call = ctx.get_tool_call_mut(&tool_call_id)?;
		println!("Got tool call: {}", &tool_call.id);

		// the user is allowed to fill in the tool call
		if args.role == "tool" {
			if let Some(function_name) = args.name && function_name != tool_call.function.name {
				return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "Function name mismatch")));
			}
			let tool_function_name = tool_call.function.name.clone();
			if let openaiapi::MessageContent::Multi(multi) = &content {
				//ctx.add_normal_message(&args.role, content)?
				ctx.add_tool_message("tool", &tool_function_name, &tool_call_id, content)?
			} else
			if let openaiapi::MessageContent::Simple(text) = &content {
				//ctx.add_normal_message(&args.role, content)?
				ctx.add_tool_message("tool", &tool_function_name, &tool_call_id, content)?
			} else {
				let mut dispatcher = tools::Dispatcher{ };
				println!("tool call id {} tool name {}", tool_call.id, tool_call.function.name);
				let tool_response = dispatcher.dispatch(&tool_call.function.name, &tool_call.function.arguments).await;
				match tool_response {
					Ok(ok_resp) => {
						// The OK response can be sent directly to the model as content
						println!("OK response: {}", &ok_resp);
						ctx.add_tool_message("tool", &tool_function_name, &tool_call_id, openaiapi::MessageContent::Simple(ok_resp));
					},
					Err(err_resp) => {
						// The error response should be appropriately encoded to send back to the
						// model, it should also be reported to the user.
						eprintln!("Error response: {}", &err_resp);
						ctx.add_tool_message("tool", &tool_function_name, &tool_call_id, openaiapi::MessageContent::Simple(err_resp));
					},
				};
			}
		} else {
			eprintln!("function is pending but you have not provided the results... also if you want the harness to do it you must provide --role tool");
			return Err(Into::<Box<dyn std::error::Error>>::into(std::io::Error::new(std::io::ErrorKind::Other, "Error tool call pending")));
		}
	} else {
		if args.role == "user" {
			if matches!(content, openaiapi::MessageContent::None()) == false {
				ctx.add_normal_message(&args.role, content);
			}
		}
		let response = if args.no_network { "No network".to_string() } else { ctx.call_api().await? };
		println!("{}", response);
	}

	ctx.save_chat()?;

	let last_message = ctx.get_last_message_mut()?;
	if last_message.role == "assistant" {
		if let Some(tool_calls) = &last_message.tool_calls {
			if tool_calls.len() > 0 {
				return Err(Into::<Box<dyn std::error::Error>>::into(openaiapi::ChatError::new(openaiapi::ChatErrorKind::ToolCallPending, "Tool call added")))
			}
		}
	} else if last_message.role == "tool" {
		if let Some(tool_call_id) = ctx.get_last_pending_tool_call_id()? {
			return Err(Box::new(openaiapi::ChatError::new(openaiapi::ChatErrorKind::ToolCallPending, "Tool call pending")))
		}
		return Err(Box::new(openaiapi::ChatError::new(openaiapi::ChatErrorKind::ToolCallCompleted, "Tool call completed")))
	} else {
		if let Some(tool_call_id) = ctx.get_last_pending_tool_call_id()? {
			return Err(Box::new(openaiapi::ChatError::new(openaiapi::ChatErrorKind::ToolCallPending, "Tool call pending")))
		}
	}
	Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
	let res = main_internal();
	match res.await {
		Ok(ok_resp) => {
			return ExitCode::from(0);
		},
		Err(err_resp) => {
			if let Some(io_err) = err_resp.downcast_ref::<std::io::Error>() {
				eprintln!("{}", io_err.to_string());
			} else
			if let Some(chat_err) = err_resp.downcast_ref::<openaiapi::ChatError>() {
				match chat_err.kind {
					openaiapi::ChatErrorKind::ToolCallCompleted => {
						return ExitCode::from(1);
					},
					openaiapi::ChatErrorKind::ToolCallPending => {
						return ExitCode::from(2);
					},
					openaiapi::ChatErrorKind::Other => {
						eprintln!("ChatErrorKind::Other {}", chat_err.message);
					},
					openaiapi::ChatErrorKind::LastMessageFromAssistant => {
						eprintln!("ChatErrorKind::LastMessageFromAssistant {}", chat_err.message);
					},
					_ => {
						eprintln!("ChatErrorKind::? {}", chat_err.message);
					},
				}
			} else {
				eprintln!("Unknown error: {}", err_resp.to_string());
			}
			return ExitCode::from(127);
		},
	};
	return ExitCode::from(127);
}

async fn get_information(url_str: &str) -> Result<(), Box<dyn std::error::Error>> {
	let url = Url::parse(url_str)?;
	let body = reqwest::get(url).await?.text().await?;
	println!("body = {:?}", body);
	Ok(())
}

