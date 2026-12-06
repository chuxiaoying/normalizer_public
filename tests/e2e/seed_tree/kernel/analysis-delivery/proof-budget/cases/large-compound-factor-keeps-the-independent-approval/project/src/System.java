class System {
    static boolean consistent(int annualFactor, int limit, boolean accepted) {
        int projected = annualFactor;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        projected = projected * projected;
        if (projected + 2 == limit + 1) {
            return accepted && projected + 2 == limit + 1;
        }
        return accepted;
    }
}
