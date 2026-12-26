#!/bin/bash
W="$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe"; I=kiro-impl-surface-overflow-draw-263a17
"$W" request --id $I --repo areka --desk test --purpose "$1" --wait 2>&1; rc=$?; echo "exit=$rc"
if [ $rc -eq 0 ]; then "${@:2}"; "$W" return --id $I 2>&1; echo "exit=$?"; fi
