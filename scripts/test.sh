set -eux

cd /data/local/tmp

chmod +x preloader
chmod 644 libpreloader_test.so

RUST_LOG=debug INJECT_PRELOAD=/data/local/tmp/libpreloader_test.so ./preloader /system/bin/app_process64 &
PID=$!

sleep 1
/system/bin/app_process64 || true

kill -SIGINT "$PID"
wait "$PID"
