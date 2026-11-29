class CanonicalChecks {
    static boolean approved(boolean manual, boolean verified, boolean active) {
        return (!manual == verified) && active;
    }
}
