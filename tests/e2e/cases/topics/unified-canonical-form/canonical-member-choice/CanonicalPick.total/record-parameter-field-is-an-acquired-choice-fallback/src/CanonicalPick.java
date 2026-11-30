class Request { int amount; }
class CanonicalPick {
    static int total(int[] values, Request request) {
        int backup = request.amount;
        int selected;
        /* @normalizer-ir selected = choose from values else backup */
        return selected;
    }
}
