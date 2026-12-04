interface Reader {
    int get();
}
class Receiver {
    int amount;
    Receiver(int amount) { this.amount = amount; }
    int read() { return amount; }
}
class Quote {
    static int run() {
        return 10 * assess(true) + assess(false);
    }
    static int assess(boolean unchanged) {
        Receiver original = new Receiver(2);
        Receiver alias = original;
        Reader bound = alias::read;
        int result = 0;
        do {
            if (unchanged) {
                result = bound.get();
            } else {
                original.amount = 7;
                result = bound.get();
                continue;
            }
            result += 3;
        } while (false);
        return result;
    }
}
