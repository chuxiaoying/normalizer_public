class Calculator { static long summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) { public long primary() { return primary; } }
