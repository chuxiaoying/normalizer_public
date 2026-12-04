class SmallLoop {
    static long check(int i) { return i; }

    static long total(long value) {
        long answer = value;
        int i = 0;
        while (i < 3) {
            answer += check(i = 0);
            i += 2;
        }
        return answer;
    }
}
