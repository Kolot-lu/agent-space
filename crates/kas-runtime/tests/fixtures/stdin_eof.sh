# Prints a ready line, reads stdin until EOF, then writes the file named by $1.
echo ready
cat > /dev/null
echo eof > "$1"
