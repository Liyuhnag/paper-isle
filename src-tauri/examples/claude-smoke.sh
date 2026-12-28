#!/bin/sh
# Offline CLI peer for the WebKit example. Require stdin and actual session reuse.
set -eu
case "$*" in
  *"--input-format stream-json"*)
    IFS= read -r init
    echo '{"type":"control_response","response":{"request_id":"paper-isle-init","subtype":"success","response":{"current_permission_mode":"default","models":[{"value":"test-sonnet","displayName":"Test Sonnet","supportedEffortLevels":["high"]}]}}}'
    case "$*" in
      *"--permission-mode dontAsk"*) exit 0 ;;
      *"--permission-mode manual"*"--model test-sonnet"*"--effort high"*) ;;
      *) exit 2 ;;
    esac
    IFS= read -r turn
    case "$turn" in *README.md*) ;; *) exit 3 ;; esac
    test "$(basename "$(pwd)")" = "桌面端测试"
    echo '{"type":"control_request","request_id":"check-write","request":{"subtype":"can_use_tool","tool_name":"Edit","input":{"file_path":"README.md","new_string":"助手写入"}}}'
    IFS= read -r answer
    case "$answer" in *'"behavior":"allow"'*) ;; *) exit 4 ;; esac
    printf '助手写入' >> README.md
    echo '# 助手新建' > 助手新建.md
    echo '{"type":"result","subtype":"success","is_error":false,"session_id":"2147ef85-8191-4a87-86fe-dcf611f0c4c2","result":"已写入磁盘"}'
    exit 0 ;;
esac
prompt=$(cat)
case "$prompt" in
  *桌面测试*) ;;
  *) exit 1 ;;
esac
case "$*" in
  *"--resume 2147ef85-8191-4a87-86fe-dcf611f0c4c1"*)
    echo '{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"继续回复中"}}}'
    sleep 10 ;;
  *)
    echo '{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"首段"}}}'
    sleep 0.25
    printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"session_id":"2147ef85-8191-4a87-86fe-dcf611f0c4c1","result":"**首段已完成。**继续\n\n1. **中文要点**\n\n> 引用文字"}' ;;
esac
