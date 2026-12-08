class InvalidSettings extends RuntimeException { InvalidSettings() { super(); } }
record Amount(int value) {
    static {
        long threshold = 2147483648L;
        long floor = 0;
        boolean enforce = true;
        if (enforce && threshold > floor) throw new InvalidSettings();
    }
}
class Calculator {
    static int run(int value) {
        return new Amount(value).value();
    }
}
