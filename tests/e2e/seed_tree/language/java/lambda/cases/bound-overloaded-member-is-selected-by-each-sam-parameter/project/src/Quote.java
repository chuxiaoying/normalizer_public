interface IntReader { int get(int value); }
interface LongReader { int get(long value); }

class Receiver {
    int read(int value) { return 2; }
    int read(long value) { return 7; }
}

class Quote {
    static int run(int units) {
        Receiver receiver = new Receiver();
        IntReader readInt = receiver::read;
        LongReader readLong = receiver::read;
        return 10 * readInt.get(units) + readLong.get(units);
    }
}
