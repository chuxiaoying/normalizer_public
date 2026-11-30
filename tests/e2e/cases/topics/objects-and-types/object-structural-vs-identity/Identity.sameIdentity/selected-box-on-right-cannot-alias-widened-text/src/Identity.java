class Box {
    int value;
}

class Identity {
    static boolean sameIdentity(Box left, Box other, String label, boolean choose) {
        Object wide = label;
        return wide == (choose ? left : other);
    }
}
