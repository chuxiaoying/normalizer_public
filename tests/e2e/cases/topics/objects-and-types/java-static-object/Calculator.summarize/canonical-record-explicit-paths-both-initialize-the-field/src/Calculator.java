class Calculator { static int summarize(int value) { return new Amount(value).primary(); } }
record Amount(int primary) {
    Amount(int primary) { if (primary < 0) { this.primary = 0; } else { this.primary = primary; } }
}
