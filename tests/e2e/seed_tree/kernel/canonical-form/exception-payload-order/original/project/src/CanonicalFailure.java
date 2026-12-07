class Rejected extends RuntimeException {
    Rejected() {}
    Rejected(String message) { super(message); }
}

class CanonicalFailure {
    static int validate(int code) {
        if (code == 2) throw new Rejected("zeta");
        if (code == 1) throw new Rejected("alpha");
        if (code == 3) throw new Rejected();
        return code;
    }
}
