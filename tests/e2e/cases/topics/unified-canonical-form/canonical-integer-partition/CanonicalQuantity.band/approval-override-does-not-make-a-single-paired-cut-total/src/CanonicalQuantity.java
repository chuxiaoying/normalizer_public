class CanonicalQuantity {
    static int band(boolean authorized, int offered, int reserved) {
        if (authorized) return 20;
        if (offered > reserved) return 10;
        throw new RuntimeException("insufficient");
    }
}
