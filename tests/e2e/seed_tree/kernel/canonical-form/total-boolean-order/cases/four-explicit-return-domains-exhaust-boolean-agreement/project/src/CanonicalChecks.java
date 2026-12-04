class CanonicalChecks {
    static boolean approved(boolean a, boolean b) {
        if (a && b) return true;
        if (a && !b) return false;
        if (!a && b) return false;
        if (!a && !b) return true;
        throw new IllegalArgumentException();
    }
}
