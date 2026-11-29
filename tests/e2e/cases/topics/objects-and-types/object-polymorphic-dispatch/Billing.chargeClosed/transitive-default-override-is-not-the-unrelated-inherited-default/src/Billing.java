interface Root {
    default int read() { return 1; }
}

interface Middle extends Root {
    default int preview() { return 90; }
}

interface Leaf extends Middle {
    default int read() { return 2; }
}

class Impl implements Leaf {}

class Billing {
    static int chargeClosed() {
        Root policy = new Impl();
        return policy.read();
    }
}
