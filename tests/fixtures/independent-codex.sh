#!/bin/sh
set -eu
if [ "$1" = debug ]; then
    printf '%s\n' '{"models":[{"slug":"draft-model","display_name":"Draft model","visibility":"list","supported_reasoning_levels":[{"effort":"low"}]}]}'
    exit
fi
test "$1" = app-server
read_request() {
    IFS= read -r frame
    case "$frame" in *"\"method\":\"$1\""*) ;; *) exit 1 ;; esac
}
read_request initialize
echo '{"id":1,"result":{}}'
read_request initialized
read_request thread/start
case "$frame" in *'"model":"draft-model"'*) ;; *) exit 1 ;; esac
echo '{"id":2,"result":{"thread":{"id":"fresh"}}}'
read_request turn/start
case "$frame" in *'"effort":"low"'*) ;; *) exit 1 ;; esac
case "$frame" in *'title and description'*) ;; *) exit 1 ;; esac
echo '{"id":3,"result":{"turn":{"id":"mine"}}}'
printf '%s\n' '{"method":"item/completed","params":{"threadId":"fresh","turnId":"mine","item":{"type":"agentMessage","text":"{\"title\":\"Independent title\",\"body\":\"Review before opening\"}"}}}'
echo '{"method":"item/completed","params":{"threadId":"another","turnId":"mine","item":{"type":"agentMessage","text":"Wrong thread"}}}'
echo '{"method":"turn/completed","params":{"threadId":"fresh","turn":{"id":"mine","status":"completed"}}}'
