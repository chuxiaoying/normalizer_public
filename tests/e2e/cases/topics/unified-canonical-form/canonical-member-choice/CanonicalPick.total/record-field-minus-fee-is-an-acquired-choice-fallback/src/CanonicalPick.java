class Request { int amount; }
class CanonicalPick {
    static int total(int[] values, Request request, int fee) {
        int backup = request.amount - fee;
        int selected;
        /* @normalizer-ir selected = choose from values else backup */
        return selected;
    }
}
