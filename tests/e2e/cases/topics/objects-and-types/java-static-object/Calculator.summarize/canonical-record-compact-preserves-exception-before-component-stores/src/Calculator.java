class Calculator { static int summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) {
    Amount { if (primary < 0) throw new IllegalArgumentException("invalid"); primary = primary + 2; }
}
