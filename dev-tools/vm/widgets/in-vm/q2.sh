journalctl -b --since "-3min" --no-pager -o cat | grep -iE "JS ERROR|widget|modal|grab" | sort | uniq -c | head -20
