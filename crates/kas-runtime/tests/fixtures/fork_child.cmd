@echo off
REM Prints ready, then keeps a child alive so kill_tree must reap the whole tree.
echo ready
start /b timeout /t 60 /nobreak > nul
timeout /t 60 /nobreak > nul
