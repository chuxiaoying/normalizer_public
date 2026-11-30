class Box { int value; }

class Identity {
    boolean sameIdentity(Box item) {
        Object receiver = this;
        return receiver == item;
    }
}

class Beans {
    static final Identity ENTRY = new Identity();
}
