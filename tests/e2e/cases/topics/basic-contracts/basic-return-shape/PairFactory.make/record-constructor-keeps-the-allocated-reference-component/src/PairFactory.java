record Part(int units) {}

record Pair(Part part) {
    boolean present() {
        return part != null;
    }
}

class PairFactory {
    static int make(int units) {
        return new Pair(new Part(units)).present() ? 11 : 22;
    }
}
