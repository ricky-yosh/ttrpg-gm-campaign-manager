type Press = { turn: number, cell: number }

let lights = 0
function play(action: Press): string {
    const x = action.cell % 3
    const y = Math.floor(action.cell / 3)
    for (let cell = 0; cell < 9; cell++) {
        const distance = Math.abs(x - cell % 3) + Math.abs(y - Math.floor(cell / 3))
        if (distance <= 1) lights ^= 1 << cell
    }
    return JSON.stringify({turn: action.turn, lights})
}

"ready"
