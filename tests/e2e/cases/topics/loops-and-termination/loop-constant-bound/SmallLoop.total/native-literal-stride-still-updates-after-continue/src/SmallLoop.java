class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 1; i < 8; i += 3) {
            if (i == 4) continue;
            answer += i;
        }
        return answer;
    }
}
