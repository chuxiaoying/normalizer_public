class Calculator {
    static int summarize(int value) {
        return new Positive(value).read() - new Other(value).read();
    }
}
class Positive { int n; Positive(int value) { this.n = value; } int read() { return n + 7; } } class Other { int n; Other(int value) { this.n = value; } int read() { return n + 2; } }
