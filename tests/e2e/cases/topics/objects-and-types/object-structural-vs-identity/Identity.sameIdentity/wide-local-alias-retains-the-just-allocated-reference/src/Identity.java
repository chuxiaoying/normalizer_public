class Identity {
    static boolean sameIdentity(Object a, Object b) {
        Object fresh = new Ticket();
        Object alias = fresh;
        return fresh == alias && alias != a;
    }
}

class Ticket {}
