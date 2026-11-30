class Box {
    int value;
}

class Identity {
    static boolean sameIdentity(Box left, String label, String fallback, boolean choose) {
        Object wide = choose ? label : fallback;
        return wide == left;
    }
}
