class Lease { boolean released; }

class Entry {
    static boolean run(Lease left, Lease right) {
        left = new Lease();
        left.released = true;
        return right.released;
    }
}
