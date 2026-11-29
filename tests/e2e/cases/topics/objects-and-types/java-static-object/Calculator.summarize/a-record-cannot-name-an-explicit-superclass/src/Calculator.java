class Measurement {}
record Amount(int primary) extends Measurement {}
class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}
