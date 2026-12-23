@echo off
REM Prints a ready line, reads stdin until EOF, then writes the file named by %1.
echo ready
findstr "^" > NUL
echo eof> %1
