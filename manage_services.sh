#!/bin/bash

SERVICES=("bank-apacs" "bank-http" "bank-iso8583" "gateway" "merchant-frontend")
PID_DIR=".pids"
LOG_DIR="logs"

mkdir -p "$PID_DIR"
mkdir -p "$LOG_DIR"

start() {
    echo "Building project..."
    cargo build
    if [ $? -ne 0 ]; then
        echo "Build failed. Exiting."
        exit 1
    fi

    echo "Starting services..."
    for service in "${SERVICES[@]}"; do
        if [ -f "$PID_DIR/$service.pid" ]; then
            pid=$(cat "$PID_DIR/$service.pid")
            if ps -p "$pid" > /dev/null; then
                echo "$service is already running (PID: $pid)"
                continue
            else
                echo "Found stale PID file for $service. Removing..."
                rm "$PID_DIR/$service.pid"
            fi
        fi

        echo "Starting $service..."
        nohup ./target/debug/"$service" > "$LOG_DIR/$service.log" 2>&1 &
        echo $! > "$PID_DIR/$service.pid"
        echo "$service started with PID $(cat "$PID_DIR/$service.pid")"
    done
}

stop() {
    echo "Stopping services..."
    for service in "${SERVICES[@]}"; do
        if [ -f "$PID_DIR/$service.pid" ]; then
            pid=$(cat "$PID_DIR/$service.pid")
            if ps -p "$pid" > /dev/null; then
                echo "Stopping $service (PID: $pid)..."
                kill "$pid"
                rm "$PID_DIR/$service.pid"
            else
                echo "$service is not running (PID $pid not found). Removing stale PID file."
                rm "$PID_DIR/$service.pid"
            fi
        else
            echo "$service is not running (no PID file)."
        fi
    done
}

case "$1" in
    start)
        start
        ;;
    stop)
        stop
        ;;
    restart)
        stop
        start
        ;;
    *)
        echo "Usage: $0 {start|stop|restart}"
        exit 1
        ;;
esac
