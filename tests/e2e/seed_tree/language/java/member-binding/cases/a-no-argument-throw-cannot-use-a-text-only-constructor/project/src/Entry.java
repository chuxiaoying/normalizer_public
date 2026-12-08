class Rejected extends RuntimeException {
    Rejected(String reason) {
        super(reason);
    }
}

class Entry {
    static int run(boolean rejected) {
        if (rejected) {
            throw new Rejected();
        }
        return 1;
    }
}
