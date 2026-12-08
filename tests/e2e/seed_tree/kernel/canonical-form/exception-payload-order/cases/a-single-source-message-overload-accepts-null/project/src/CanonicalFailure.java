class ModelFailure extends RuntimeException {
    ModelFailure(String message) { super(message); }
}

class CanonicalFailure {
    static int validate(int code) {
        if (code == 0) throw new ModelFailure(null);
        return code;
    }
}
