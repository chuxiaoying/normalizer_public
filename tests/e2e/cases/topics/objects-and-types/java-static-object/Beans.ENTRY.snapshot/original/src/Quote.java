class Quote {
    final int amount = 7;

    Quote() {}

    Quote snapshot() {
        return this;
    }
}

class Beans {
    static final Quote ENTRY = new Quote();
}
