class Calculator { static int summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) { public static int primary() { return 7; } }
