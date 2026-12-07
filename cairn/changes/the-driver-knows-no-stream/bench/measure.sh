#!/usr/bin/env bash
# measure.sh BIN: instructions:u per iteration per mode, from two counts.
bin=$1
for mode in peek until read write noop; do
  n1=100000; n2=300000
  a=$(taskset -c 12 perf stat -x, -e instructions:u "$bin" $mode $n1 2>&1 >/dev/null | grep instructions | cut -d, -f1)
  b=$(taskset -c 12 perf stat -x, -e instructions:u "$bin" $mode $n2 2>&1 >/dev/null | grep instructions | cut -d, -f1)
  echo "$mode $(( (b - a) / (n2 - n1) ))"
done
