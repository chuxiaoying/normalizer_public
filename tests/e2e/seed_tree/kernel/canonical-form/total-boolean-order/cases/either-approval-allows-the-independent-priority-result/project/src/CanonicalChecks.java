class CanonicalChecks {
    static int tier(boolean authorized, boolean review, boolean priority) {
        if (!(authorized | review)) throw new RuntimeException("not approved");
        return priority ? 20 : 10;
    }
}
