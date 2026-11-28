class Calculator { static int summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) {
    Amount { int step = 2; primary = primary + step; }
}
