#!/bin/bash
# decisions.sh [new]: has our AI model sort the messages in decisions.json again, for the website. With "new", only those
# without answers. It needs OPENROUTER_API_KEY, and CARGO can be another command than cargo.
cd "$(dirname "$0")/../.." || exit 1
exec ${CARGO:-cargo} run -q -p clankemon-mind --example decisions -- "$PWD/site/build/decisions.json" "$@"
