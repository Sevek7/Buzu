export function clockTime(hour: number) {
  return { time: `${hour % 12 || 12}:00`, period: hour < 12 ? 'AM' : 'PM' };
}
