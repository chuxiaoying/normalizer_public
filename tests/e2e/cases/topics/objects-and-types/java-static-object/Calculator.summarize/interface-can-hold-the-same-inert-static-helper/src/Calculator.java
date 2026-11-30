class Helper {
    int bump(int value) { return value + 2; }
}
interface Globals {
    public static final Helper ENTRY = new Helper();
}
class Calculator {
    static int summarize(int value) { return Globals.ENTRY.bump(value); }
}
