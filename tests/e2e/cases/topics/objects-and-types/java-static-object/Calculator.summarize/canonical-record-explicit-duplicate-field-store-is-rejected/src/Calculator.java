class Calculator { static int summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) {
    Amount(int primary) { this.primary = primary; this.primary = 1; }
}
