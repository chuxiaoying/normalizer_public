class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 9; i >= 2; i -= 2) {
            if (i == 5) break;
            answer += i;
        }
        return answer;
    }
}
