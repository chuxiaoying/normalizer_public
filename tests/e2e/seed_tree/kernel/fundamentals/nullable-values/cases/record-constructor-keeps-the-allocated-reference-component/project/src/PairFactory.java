record Part(int units) {}

record Pair(Part part) {
    int unitsOrDefault() {
        return part != null ? part.units() : 22;
    }
}

class PairFactory {
    static int make(int units) {
        return new Pair(new Part(units)).unitsOrDefault();
    }
}
