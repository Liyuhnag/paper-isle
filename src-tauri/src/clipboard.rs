// Use AppKit for explicit editor menu actions. A webview's asynchronous
// clipboard permission may expire before it has converted a picture to PNG.
use crate::files::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Content {
    Text(String),
    Png(String),
}

fn write(board: &NSPasteboard, content: Content) -> Result<()> {
    let ok = match content {
        Content::Text(text) => {
            board.clearContents();
            board.setString_forType(
                &NSString::from_str(&text),
                &NSString::from_str("public.utf8-plain-text"),
            )
        }
        Content::Png(encoded) => {
            let data = STANDARD.decode(encoded).map_err(|_| "图片数据无效")?;
            if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err("图片数据无效".into());
            }
            board.clearContents();
            board.setData_forType(
                Some(&NSData::with_bytes(&data)),
                &NSString::from_str("public.png"),
            )
        }
    };
    if ok {
        Ok(())
    } else {
        Err("无法写入剪贴板".into())
    }
}

fn read(board: &NSPasteboard, images: bool) -> Result<Content> {
    if let Some(text) = board.stringForType(&NSString::from_str("public.utf8-plain-text")) {
        return Ok(Content::Text(text.to_string()));
    }
    if images {
        if let Some(data) = board.dataForType(&NSString::from_str("public.png")) {
            return Ok(Content::Png(STANDARD.encode(data.to_vec())));
        }
    }
    Err("剪贴板中没有可粘贴的内容".into())
}

#[tauri::command]
pub fn copy_content(content: Content) -> Result<()> {
    write(&NSPasteboard::generalPasteboard(), content)
}
#[tauri::command]
pub fn paste_content(images: bool) -> Result<Content> {
    read(&NSPasteboard::generalPasteboard(), images)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_pasteboard_roundtrip() {
        let board = NSPasteboard::pasteboardWithUniqueName();
        write(&board, Content::Text("**原文**\n第二行".into())).unwrap();
        assert_eq!(
            read(&board, false).unwrap(),
            Content::Text("**原文**\n第二行".into())
        );
        let image = STANDARD.encode(include_bytes!("../icons/32x32.png"));
        write(&board, Content::Png(image.clone())).unwrap();
        assert!(read(&board, false).is_err());
        assert_eq!(read(&board, true).unwrap(), Content::Png(image));
        board.clearContents();
    }
}
