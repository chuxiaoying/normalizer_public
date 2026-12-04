record Amount(int quantity) { Amount() { this(9); } }
class Calculator { static int summarize() { return new Amount().quantity(); } }
