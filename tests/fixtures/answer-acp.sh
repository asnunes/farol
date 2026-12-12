#!/bin/sh
set -eu
read_request() {
    IFS= read -r request
    case "$request" in *"\"method\":\"$1\""*) ;; *) exit 1;; esac
}
update() {
    printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"original","update":%s}}\n' "$1"
}
read_request initialize
version=2
if [ "$FAROL_TEST_ACP" = 1 ]; then version=1; fi
echo "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":$version,\"agentCapabilities\":{\"loadSession\":true}}}"
if [ "$version" = 1 ]; then read_request session/load; else read_request session/resume; fi
case "$request" in *'"sessionId":"original"'*) ;; *) exit 1;; esac
if [ "$FAROL_TEST_ACP" = refused ]; then
    echo '{"jsonrpc":"2.0","id":2,"error":{"code":-32600,"message":"thread_active_writer"}}'
    exit
fi
update '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Replayed answer"}}'
echo '{"jsonrpc":"2.0","id":2,"result":{}}'
read_request session/prompt
if [ "$FAROL_TEST_ACP" = working ]; then
    while [ ! -f finish-turn ]; do sleep 0.05; done
fi
case "$request" in *'farol thread reply'*|*'farol thread ack'*|*'farol github draft'*|*'farol pending write'*) exit 1;; esac
if [ "$FAROL_TEST_ACP" = lost ]; then exit; fi
if [ "$version" = 2 ]; then
    update '{"sessionUpdate":"user_message","messageId":"question"}'
fi
if [ "$FAROL_TEST_ACP" = draft ]; then
    update '{"sessionUpdate":"agent_message_chunk","messageId":"answer","content":{"type":"text","text":"{\"title\":\"Proposed title\",\"body\":\"Editable description\"}"}}'
elif [ "$FAROL_TEST_ACP" != empty ]; then
    update '{"sessionUpdate":"agent_message_chunk","messageId":"answer","content":{"type":"text","text":"Ans"}}'
    update '{"sessionUpdate":"agent_message_chunk","messageId":"answer","content":{"type":"text","text":"wer."}}'
fi
if [ "$version" = 2 ]; then
    update '{"sessionUpdate":"state_update","state":"idle","stopReason":"end_turn"}'
    echo '{"jsonrpc":"2.0","id":3,"result":{"messageId":"question"}}'
else
    echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'
fi
