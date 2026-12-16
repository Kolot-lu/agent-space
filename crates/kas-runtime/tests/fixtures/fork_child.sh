#!/bin/sh
# Prints ready, then keeps a grandchild alive so kill_tree must reap the whole tree.
echo "ready"
sleep 60 &
sleep 60
