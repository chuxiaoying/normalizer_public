class Calculator {
    static int summarize() { return Holder.active(); }
}

class BadStartup extends Error {}

class Holder {
    static {
        if (true) throw new BadStartup();
    }
    static int active() { return 7; }
}
