; The first code in game.bin, at 5000: cate.s calls it once the console is set up.
	cseg
	call	Main_
	ret
	extrn	Main_
