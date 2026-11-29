class CanonicalChecks {
    static boolean approved(boolean address, boolean balance) {
        return address | (address != balance);
    }
}
